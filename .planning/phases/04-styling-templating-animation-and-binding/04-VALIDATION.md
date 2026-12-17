---
phase: "04"
slug: "styling-templating-animation-and-binding"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: false
wave_0_complete: false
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

Filled by the planner from 04-RESEARCH.md § Validation Architecture (requirement → test map):

| Req ID | Automated Command | File Exists |
|--------|-------------------|-------------|
| RES-01 | `cargo test -p uno-styling --test resource_dictionary` | ❌ W0 |
| RES-02/05 | `cargo test -p uno-styling --test theme_resource` + `cargo test -p uno-element --test theme_flip` | ❌ W0 |
| RES-03/04 | `cargo test -p uno-styling --test style` + `cargo test -p uno-element --test default_style` | ❌ W0 |
| ANIM-01 | `cargo test -p uno-anim --test storyboard` | ❌ W0 |
| ANIM-02 | `cargo test -p uno-anim --test easing --test key_frames` | ❌ W0 |
| ANIM-03 | `cargo test -p uno-element --test theme_animations` | ❌ W0 |
| ANIM-04 | `cargo test -p uno-anim --test dependent_seam` | ❌ W0 |
| TMPL-01/02/03 | `cargo test -p uno-element --test templates` | ❌ W0 |
| TMPL-04 | `cargo test -p uno-element --test visual_state_manager` | ❌ W0 |
| TMPL-05 | `cargo test -p uno-element --test data_templates` | ❌ W0 |
| BIND-01/02 | `cargo test -p uno-binding` | ❌ W0 |
| BIND-04 | `cargo test -p uno-binding --test diagnostics` | ❌ W0 |
| D-06 | `cargo test -p uno-element --test strict_diagnostics` | ❌ W0 |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `crates/uno-styling`, `crates/uno-anim`, `crates/uno-binding` scaffolds + `[workspace.dependencies]` entries
- [ ] `uno-props` foundation changes F-1..F-6 with unit tests
- [ ] API-model patches → `api-gen generate` → `ids.lock` append → `bindings/c/uno.h` regenerated → `capi-header-check` green
- [ ] `port-status --capture` for new Uno test files; re-disposition `awaiting:phase4:*` to plan tokens

---

## Manual-Only Verifications

*All phase behaviors have automated verification.*

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 60s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
