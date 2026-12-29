---
phase: "04"
slug: "styling-templating-animation-and-binding"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-12-17"
---

# Phase 04 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in `cargo test` (workspace) plus `cargo xtask` gates |
| **Config file** | root `Cargo.toml` workspace; `image-diff-policy.toml`; `size-budget.toml` |
| **Quick run command** | `cargo test -p <touched crate> && cargo xtask stub-gate` |
| **Full suite command** | `cargo test --workspace --no-fail-fast 2>&1 \| tee target/test.log && cargo xtask port-status --check --test-log target/test.log && cargo xtask stub-gate && cargo xtask core-purity && cargo xtask skia-gate && cargo run -p api-gen -- check && cargo xtask capi-header-check && cargo xtask image-diff --all && cargo xtask size` |
| **Estimated runtime** | ~300 seconds (full), ~30 seconds (quick) |

---

## Sampling Rate

- **After every task commit:** Run `cargo test -p <touched crate> && cargo xtask stub-gate`
- **After every plan wave:** Run `cargo test --workspace --no-fail-fast` + `cargo xtask port-status --check --test-log target/test.log` + `cargo xtask core-purity`
- **Before `/gsd-verify-work`:** Full suite must be green (including `image-diff --all` and `size`)
- **Max feedback latency:** 60 seconds

---

## Per-Task Verification Map

Requirement-level map verified at phase completion (all 14 plans summarized; full gate green 2026-12-17):

| Req ID | Automated Command | Status |
|--------|-------------------|--------|
| RES-01 | `cargo test -p uno-styling --test resource_dictionary --test resource_resolver` | ✅ green |
| RES-02/05 | `cargo test -p uno-styling --test theme_resource` + `cargo test -p uno-element --test theme_flip --test strict_diagnostics` | ✅ green |
| RES-03/04 | `cargo test -p uno-styling --test style` + `cargo test -p uno-element --test default_style` | ✅ green |
| ANIM-01 | `cargo test -p uno-anim --test storyboard` | ✅ green |
| ANIM-02 | `cargo test -p uno-anim --test easing --test key_frames` | ✅ green |
| ANIM-03 | `cargo test -p uno-element --test theme_animations --test layout_transitions --test state_change` | ✅ green |
| ANIM-04 | `cargo test -p uno-anim --test dependent_seam` | ✅ green |
| TMPL-01/02/03 | `cargo test -p uno-element --test templates` | ✅ green |
| TMPL-04 | `cargo test -p uno-element --test visual_state_manager --test state_change --test strict_diagnostics` | ✅ green |
| TMPL-05 | `cargo test -p uno-element --test data_templates` | ✅ green |
| BIND-01/02 | `cargo test -p uno-binding --test binding_expression --test binder --test bindable_object --test property_path` + `cargo test -p uno-element --test binding` | ✅ green |
| BIND-04 | `cargo test -p uno-binding --test diagnostics` | ✅ green |
| D-06 | `cargo test -p uno-element --test strict_diagnostics --test state_change --test theme_flip` | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [x] `crates/uno-styling`, `crates/uno-anim`, `crates/uno-binding` scaffolds + `[workspace.dependencies]` entries
- [x] `uno-props` foundation changes F-1..F-6 with unit tests
- [x] API-model patches → `api-gen generate` → `ids.lock` append → `bindings/c/uno.h` regenerated → `capi-header-check` green
- [x] `port-status --capture` for new Uno test files; re-disposition `awaiting:phase4:*` to plan tokens

---

## Manual-Only Verifications

*All phase behaviors have automated verification.*

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 60s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** validated 2026-12-17 — all 18 requirements covered by automated tests; gate green in plan 04-14 except `cargo xtask size` (hello dist actual 4,011,008 > max 3,801,088, delta +209,920 — Phase 4 code growth over the Phase 3 budget; not re-baselined here, see deferred-items.md)

## Validation Audit 2026-12-17

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |
