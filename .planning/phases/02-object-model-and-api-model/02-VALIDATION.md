---
phase: "2"
slug: "object-model-and-api-model"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-15"
---

# Phase 2 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in `#[test]` (cargo test), Miri for the refcount module, C harness (clang/cc) |
| **Config file** | root `Cargo.toml` workspace; `.github/workflows/ci.yml` |
| **Quick run command** | `cargo test -p <crate>` |
| **Full suite command** | `cargo test --workspace && cargo xtask stub-gate && cargo xtask port-status --check && cargo run -p api-gen -- check && cargo xtask capi-header-check` |
| **Estimated runtime** | ~60–180 seconds (Rust workspace tests + gates; Miri and C harness in CI) |

---

## Sampling Rate

- **After every task commit:** Run `cargo test -p <touched crate>` + `cargo xtask stub-gate`
- **After every plan wave:** Run the full suite command above
- **Before `/gsd-verify-work`:** Full suite green + Miri job + C harness + size budget green
- **Max feedback latency:** 180 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 02-01-xx | 01 | 1 | TOOL-01, TOOL-02 | T-02-SC | Gate rejects `todo!`, `unimplemented!`, non-waiver `#[ignore]`; tracker check | unit + CI | `cargo test -p xtask && cargo xtask stub-gate` | ❌ W0 | ⬜ pending |
| 02-02-xx | 02 | 1 | ABI-01 | T-02-SC | Extractor → model; IDs preserved; fingerprint; drift | unit | `cargo test -p api-gen` | partial (`tools/api-gen/tests/model.rs`) | ⬜ pending |
| 02-03-xx | 03 | 1 | OBJM-06 | — | Converters (Thickness "1,2", GridLength, brush, geometry, Duration, KeyTime, Matrix, Color) | unit | `cargo test -p uno-base converters` | ❌ | ⬜ pending |
| 02-04-xx | 04 | 2 | OBJM-01 | — | Create by name from static tables, no startup registration | unit | `cargo test -p uno-meta` | ❌ | ⬜ pending |
| 02-05-xx | 05 | 2 | OBJM-02, OBJM-03, ABI-03 | T-02-01 / T-02-02 | Precedence matrix + callback order; Value tag checked against property kind | unit | `cargo test -p uno-props precedence` | ❌ | ⬜ pending |
| 02-06-xx | 06 | 3 | OBJM-04, OBJM-05 | — | Attached + inherited (DataContext, FlowDirection, fonts cross-DP, theme walk) | unit | `cargo test -p uno-element inheritance` | ❌ | ⬜ pending |
| 02-07-xx | 07 | 3 | OBJM-07, OBJM-08 | T-02-03 | Observable vector notifications; post/timer only inside pump on fake clock | unit | `cargo test -p uno-dispatch -p uno-props` | uno-host has 5 tests | ⬜ pending |
| 02-08-xx | 08 | 3 | OBJM-09 | T-02-04 | 10k wide + 10k deep drop → live count 0; handler self-ref drops; Foreign release take-once | unit + Miri | `cargo test -p uno-base lifetime` / `cargo +nightly-2026-11-07 miri test -p uno-base` | ❌ | ⬜ pending |
| 02-09-xx | 09 | 4 | TREE-01, TREE-02 | — | Enter/Leave sync; Loaded deferred in handler order; Unloaded queued pre-order; FindName scopes | unit | `cargo test -p uno-element loaded_order` / `namescope` | ❌ | ⬜ pending |
| 02-10-xx | 10 | 4 | TREE-03, ABI-01 | T-02-05 | Bubble, Handled, handledEventsToo, OriginalSource; C harness create/set/get/Foreign/callback/stale handle | unit + integration (C) | `cargo test -p uno-element routed` + `cc tests/c/capi_harness.c -Ibindings/c target/debug/libuno_capi.a -lpthread -ldl -lm && ./a.out` | ❌ (`header_smoke.c` is compile-only) | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `tools/xtask` stub-gate + port-status (02-01 lands before any ported file)
- [ ] Root `Cargo.toml` `[workspace.lints.clippy]` `todo`/`unimplemented`/`ignore_without_reason` = "deny"; CI step `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] CI jobs: `api-gen check`, capi header diff, Miri (nightly pin + `miri` component), C harness (ubuntu)
- [ ] `tracking/DEVIATIONS.md` and `tracking/upstream-tests/` captured inventories

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| *(none)* | — | — | All phase behaviors have automated verification |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 180s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
